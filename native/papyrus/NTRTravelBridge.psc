Scriptname NTRTravelBridge Hidden

Bool Function Allowed(Int slot, Int token) Global Native
Function Acknowledge(Int slot, Int token) Global Native

Function Assign(Quest q, Int slot, Int token, Int actorAliasID, Int targetAliasID, Actor traveller, ObjectReference target) Global
    If !Allowed(slot, token) || !q || !traveller || !target
        Return
    EndIf
    ReferenceAlias actorAlias = q.GetAlias(actorAliasID) as ReferenceAlias
    ReferenceAlias targetAlias = q.GetAlias(targetAliasID) as ReferenceAlias
    If !actorAlias || !targetAlias
        Acknowledge(slot, token)
        Return
    EndIf
    targetAlias.ForceRefTo(target)
    If !Allowed(slot, token)
        Return
    EndIf
    actorAlias.ForceRefTo(traveller)
    If Allowed(slot, token) && actorAlias.GetActorReference() == traveller && targetAlias.GetReference() == target
        traveller.EvaluatePackage()
    EndIf
    Acknowledge(slot, token)
EndFunction

Function ClearSlot(Quest q, Int slot, Int token, Int actorAliasID, Int targetAliasID, Actor traveller, ObjectReference ignored) Global
    If !Allowed(slot, token) || !q
        Return
    EndIf
    ReferenceAlias actorAlias = q.GetAlias(actorAliasID) as ReferenceAlias
    ReferenceAlias targetAlias = q.GetAlias(targetAliasID) as ReferenceAlias
    If !actorAlias || !targetAlias
        Acknowledge(slot, token)
        Return
    EndIf
    Actor oldActor = actorAlias.GetActorReference()
    If !Allowed(slot, token)
        Return
    EndIf
    actorAlias.Clear()
    If !Allowed(slot, token)
        Return
    EndIf
    targetAlias.Clear()
    If oldActor
        oldActor.EvaluatePackage()
    ElseIf traveller
        traveller.EvaluatePackage()
    EndIf
    If !actorAlias.GetReference() && !targetAlias.GetReference()
        Acknowledge(slot, token)
    EndIf
EndFunction
