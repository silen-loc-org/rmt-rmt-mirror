// A turnstile and turn-tracker: a finite state machine written with nested when and labelled break/continue,
// an enum with a transition function, a Stack built from an ArrayList, a checksum over the event log, and
// a final summary built with buildString and a repeat loop.
enum class Gate { LOCKED, UNLOCKED, BROKEN }

enum class Input(val code: Char) { COIN('c'), PUSH('p'), KICK('k'), RESET('r') }

class Turnstile(initial: Gate = Gate.LOCKED) {
    private val history = ArrayList<Gate>()
    var gate: Gate = initial
        private set
    var coins = 0
        private set
    var passed = 0
        private set

    init {
        history.add(initial)
    }

    fun feed(input: Input): String {
        val before = gate
        val reply = when (gate) {
            Gate.LOCKED -> when (input) {
                Input.COIN -> {
                    coins++
                    gate = Gate.UNLOCKED
                    "unlocked"
                }
                Input.KICK -> "ouch"
                else -> "still locked"
            }
            Gate.UNLOCKED -> when (input) {
                Input.PUSH -> {
                    passed++
                    gate = Gate.LOCKED
                    "passed"
                }
                Input.COIN -> "refund"
                Input.KICK -> {
                    gate = Gate.BROKEN
                    "broken"
                }
                Input.RESET -> "idle"
            }
            Gate.BROKEN -> if (input == Input.RESET) {
                gate = Gate.LOCKED
                "repaired"
            } else {
                "out of order"
            }
        }
        if (gate != before) history.add(gate)
        return reply
    }

    fun transitions(): List<Gate> = history.toList()
}

class Stack<T> {
    private val items = ArrayList<T>()
    fun push(x: T) {
        items.add(x)
    }

    fun pop(): T = items.removeAt(items.size - 1)
    fun isEmpty(): Boolean = items.isEmpty()
    fun size(): Int = items.size
}

fun checksum(s: String): Int {
    var h = 7
    for (ch in s) h = (h * 31 + ch.code) % 100_003
    return h
}

fun main() {
    val t = Turnstile()
    val script = "pc pcpkp rcrk cc pp"
    val replies = Stack<String>()
    val log = StringBuilder()
    scan@ for (ch in script) {
        if (ch == ' ') continue@scan
        val input = Input.entries.firstOrNull { it.code == ch }
        if (input == null) {
            log.append('?')
            continue@scan
        }
        val reply = t.feed(input)
        replies.push(reply)
        log.append(ch)
        if (t.gate == Gate.BROKEN && input == Input.RESET) break@scan
    }
    println(log)
    println("coins=${t.coins} passed=${t.passed} gate=${t.gate}")
    println(t.transitions())
    val all = ArrayList<String>()
    while (!replies.isEmpty()) all.add(replies.pop())
    println(all)
    println(replies.size())
    println(checksum(log.toString()))
    val summary = buildString {
        repeat(3) { i -> append("[$i]") }
        append(" ")
        append(Gate.entries.joinToString("|") { it.name.first().toString() })
    }
    println(summary)
    println(Turnstile(Gate.UNLOCKED).gate)
}
