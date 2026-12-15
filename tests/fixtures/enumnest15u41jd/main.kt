enum class Gate { LOCKED, UNLOCKED, BROKEN }

enum class Input { COIN, PUSH, KICK, RESET }

fun feed(gate: Gate, input: Input): String {
    return when (gate) {
        Gate.LOCKED -> when (input) {
            Input.COIN -> "unlocked"
            Input.KICK -> "ouch"
            else -> "still locked"
        }
        Gate.UNLOCKED -> when (input) {
            Input.PUSH -> "passed"
            Input.RESET -> "idle"
            else -> "other"
        }
        Gate.BROKEN -> "broken"
    }
}

fun main() {
    println(feed(Gate.LOCKED, Input.COIN))
    println(feed(Gate.UNLOCKED, Input.PUSH))
    println(feed(Gate.BROKEN, Input.KICK))
}
