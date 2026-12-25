Scriptname NTRCombatBridge Hidden

Bool Function Allowed(Int ticket) Global Native

Function Engage(Actor source, Actor opponent, Int ticket) Global
    If source && opponent && !source.IsDead() && !opponent.IsDead() && Allowed(ticket)
        source.StartCombat(opponent)
    EndIf
EndFunction
