Scriptname NTRSexLabBridge Hidden

; Called by the SKSE bridge's static VM dispatch; no attached script or quest is needed.
Function Probe(String ticket) Global
    SexLabFramework api = SexLabUtil.GetAPI()
    ProbeResult(ticket, api != None && api.Enabled)
EndFunction

Function StartOwned(String hook, Actor[] actors) Global
    If !CanPrepare(hook) || actors.Length < 1 || actors.Length > 5
        Return
    EndIf
    SexLabFramework api = SexLabUtil.GetAPI()
    If !api || !api.Enabled
        StartResult(hook, False)
        Return
    EndIf

    Int i = 0
    While i < actors.Length
        Actor participant = actors[i]
        If !participant || participant.IsChild() || !api.IsValidActor(participant) || api.IsActorActive(participant) || api.FindActorController(participant) >= 0 || actors.Find(participant) != i
            StartResult(hook, False)
            Return
        EndIf
        i += 1
    EndWhile

    If !CanPrepare(hook)
        Return
    EndIf
    sslThreadModel model = api.NewThread(5.0)
    If !model
        StartResult(hook, False)
        Return
    EndIf
    model.SetHook(hook)
    If !CanPrepare(hook) || !HasExactHook(model, hook) || !model.AddActors(actors)
        ReleasePreparation(model, hook)
        StartResult(hook, False)
        Return
    EndIf
    ; Bind the actual sender before StartThread can emit any event. A pool slot
    ; number alone is never authority to stop or to report a lifecycle event.
    If !HasExactHook(model, hook) || !BindOwned(hook, model.tid, model as Quest)
        ReleasePreparation(model, hook)
        StartResult(hook, False)
        Return
    EndIf
    sslThreadController controller = model.StartThread()
    StartResult(hook, controller != None && controller == (model as sslThreadController) && HasExactHook(controller, hook))
EndFunction

Function ReleasePreparation(sslThreadModel model, String hook) Global
    If model && model.GetState() == "Making" && HasExactHook(model, hook)
        model.Initialize()
    EndIf
EndFunction

Function CheckRelease(String hook, Int threadId) Global
    SexLabFramework api = SexLabUtil.GetAPI()
    If api
        sslThreadController controller = api.GetController(threadId)
        If controller && (controller.GetState() == "Unlocked" || !HasExactHook(controller, hook))
            Released(hook, threadId)
        EndIf
    EndIf
EndFunction

Function Released(String hook, Int threadId) Global Native

Function CheckActor(String ticket, Actor participant) Global
    SexLabFramework api = SexLabUtil.GetAPI()
    If api && participant && !api.IsActorActive(participant) && api.FindActorController(participant) < 0
        ActorFree(ticket, participant)
    EndIf
EndFunction

Function ActorFree(String ticket, Actor participant) Global Native

Function StopOwned(String hook, Int threadId) Global
    SexLabFramework api = SexLabUtil.GetAPI()
    If !api
        StopResult(hook, False)
        Return
    EndIf
    sslThreadController controller = api.GetController(threadId)
    If !controller || !HasExactHook(controller, hook)
        StopResult(hook, False)
        Return
    EndIf
    String phase = controller.GetState()
    If phase == "Ending" || phase == "Frozen" || phase == "Unlocked" || !ConfirmStop(hook, threadId, controller as Quest)
        StopResult(hook, False)
        Return
    EndIf
    controller.EndAnimation(True)
    phase = controller.GetState()
    StopResult(hook, HasExactHook(controller, hook) && controller.FastEnd && (phase == "Ending" || phase == "Frozen"))
EndFunction

Bool Function HasExactHook(sslThreadModel model, String hook) Global
    If !model || hook == ""
        Return False
    EndIf
    String[] hooks = model.GetHooks()
    Return hooks && hooks.Find(hook) >= 0
EndFunction

Function ProbeResult(String ticket, Bool ready) Global Native
Bool Function CanPrepare(String hook) Global Native
Bool Function BindOwned(String hook, Int threadId, Quest sender) Global Native
Function StartResult(String hook, Bool started) Global Native
Bool Function ConfirmStop(String hook, Int threadId, Quest sender) Global Native
Function StopResult(String hook, Bool stopped) Global Native
