import java.util.EnumMap

enum class Op(val symbol: String, val prec: Int) {
    ADD("+", 1) {
        override fun apply(a: Long, b: Long) = a + b
    },
    SUB("-", 1) {
        override fun apply(a: Long, b: Long) = a - b
    },
    MUL("*", 2) {
        override fun apply(a: Long, b: Long) = a * b
    },
    DIV("/", 2) {
        override fun apply(a: Long, b: Long): Long {
            if (b == 0L) throw ArithmeticException("div by zero")
            return a / b
        }
    };

    abstract fun apply(a: Long, b: Long): Long

    companion object {
        private val bySymbol: Map<String, Op> = entries.associateBy { it.symbol }

        fun of(s: String): Op? = bySymbol[s]
    }
}

enum class State { IDLE, RUNNING, DONE, FAILED }

class Machine {
    var state: State = State.IDLE
        private set

    private val trail = EnumMap<State, Int>(State::class.java)

    fun transition(next: State): Boolean {
        val ok = when (state) {
            State.IDLE -> next == State.RUNNING
            State.RUNNING -> next == State.DONE || next == State.FAILED
            State.DONE, State.FAILED -> false
        }
        if (ok) {
            state = next
            trail[next] = (trail[next] ?: 0) + 1
        }
        return ok
    }

    fun report(): String = State.entries.joinToString(",") { "${it.name.take(2)}=${trail[it] ?: 0}" }
}

fun evalRpn(tokens: List<String>): Long {
    val stack = ArrayDeque<Long>()
    for (t in tokens) {
        val op = Op.of(t)
        if (op == null) {
            stack.addLast(t.toLong())
        } else {
            val b = stack.removeLast()
            val a = stack.removeLast()
            stack.addLast(op.apply(a, b))
        }
    }
    return stack.single()
}

fun infixToRpn(expr: String): List<String> {
    val out = mutableListOf<String>()
    val ops = ArrayDeque<Op>()
    for (tok in expr.split(" ").filter { it.isNotEmpty() }) {
        val op = Op.of(tok)
        if (op != null) {
            while (ops.isNotEmpty() && ops.last().prec >= op.prec) out += ops.removeLast().symbol
            ops.addLast(op)
        } else {
            out += tok
        }
    }
    while (ops.isNotEmpty()) out += ops.removeLast().symbol
    return out
}

fun main() {
    println(Op.entries.map { "${it.name}${it.symbol}${it.prec}" })
    println(Op.of("*")?.apply(6, 7))
    println(Op.of("%"))
    println(Op.DIV.ordinal + Op.ADD.compareTo(Op.MUL) * 10)
    println(Op.valueOf("SUB").apply(3, 10))
    println(runCatching { Op.DIV.apply(1, 0) }.exceptionOrNull()?.message)
    println(Op.MUL.javaClass == Op.ADD.javaClass)
    println(Op.ADD.declaringJavaClass == Op::class.java)

    val m = Machine()
    println(m.transition(State.DONE))
    println(m.transition(State.RUNNING))
    println(m.transition(State.DONE))
    println(m.transition(State.RUNNING))
    println(m.state)
    println(m.report())

    val rpn = infixToRpn("3 + 4 * 2 - 10 / 5")
    println(rpn.joinToString(" "))
    println(evalRpn(rpn))
    println(evalRpn(listOf("2", "3", "*", "7", "-")))
    println(runCatching { evalRpn(listOf("1", "0", "/")) }.isFailure)
    println(State.entries.filter { it.name.length > 4 })
    val label = when (m.state) {
        State.IDLE -> "idle"
        State.RUNNING -> "run"
        State.DONE -> "done"
        State.FAILED -> "failed"
    }
    println(label)
}
