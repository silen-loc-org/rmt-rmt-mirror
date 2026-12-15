// Command parser: sealed commands, a Triple result, tokenizer with Char tests and a with/apply builder.
sealed class Cmd {
    data class Push(val value: Int) : Cmd()
    data class Pop(val times: Int = 1) : Cmd()
    object Add : Cmd() {
        override fun toString(): String = "Add"
    }
    object Mul : Cmd() {
        override fun toString(): String = "Mul"
    }
    class Unknown(val token: String) : Cmd() {
        override fun toString(): String = "Unknown($token)"
    }
}

class Program(val name: String) {
    val commands = ArrayList<Cmd>()
    var notes: String = ""

    fun add(cmd: Cmd): Program = apply { commands.add(cmd) }

    fun render(): String = buildString {
        append(name).append(':')
        for (c in commands) append(' ').append(c.toString())
    }
}

fun tokenize(src: String): List<String> {
    val out = mutableListOf<String>()
    val cur = StringBuilder()
    for (ch in src) {
        when {
            ch.isWhitespace() -> if (cur.isNotEmpty()) {
                out.add(cur.toString())
                cur.clear()
            }
            ch.isLetterOrDigit() || ch == '-' -> cur.append(ch)
            else -> {
                if (cur.isNotEmpty()) {
                    out.add(cur.toString())
                    cur.clear()
                }
                out.add(ch.toString())
            }
        }
    }
    if (cur.isNotEmpty()) out.add(cur.toString())
    return out
}

fun parse(tokens: List<String>): Triple<List<Cmd>, Int, List<String>> {
    val cmds = ArrayList<Cmd>()
    var errors = 0
    val problems = ArrayList<String>()
    var i = 0
    while (i < tokens.size) {
        val t = tokens[i]
        val cmd = when {
            t == "add" -> Cmd.Add
            t == "mul" -> Cmd.Mul
            t == "pop" -> {
                val n = tokens.getOrNull(i + 1)?.toIntOrNull()
                if (n != null) i++
                Cmd.Pop(n ?: 1)
            }
            t.toIntOrNull() != null -> Cmd.Push(t.toInt())
            else -> Cmd.Unknown(t)
        }
        if (cmd is Cmd.Unknown) {
            errors++
            problems += "unknown '${cmd.token}' at $i"
        }
        cmds.add(cmd)
        i++
    }
    return Triple(cmds, errors, problems)
}

fun run(cmds: List<Cmd>): Int {
    val stack = ArrayDeque<Int>()
    for (c in cmds) {
        when (c) {
            is Cmd.Push -> stack.addLast(c.value)
            is Cmd.Pop -> repeat(c.times) { if (stack.isNotEmpty()) stack.removeLast() }
            Cmd.Add -> stack.addLast(stack.removeLast() + stack.removeLast())
            Cmd.Mul -> stack.addLast(stack.removeLast() * stack.removeLast())
            is Cmd.Unknown -> Unit
        }
    }
    return stack.lastOrNull() ?: 0
}

fun main() {
    val src = "1 2 add 3 mul pop 2 4 bogus-x ? 9 -5 add"
    val tokens = tokenize(src)
    println(tokens)
    val (cmds, errors, problems) = parse(tokens)
    println("commands=${cmds.size} errors=$errors")
    problems.forEach(::println)
    println(cmds.take(4))
    println("result=${run(cmds)}")

    val prog = Program("calc").add(Cmd.Push(7)).add(Cmd.Pop()).add(Cmd.Pop(3))
    prog.notes = "demo"
    println(prog.render())
    println(prog.notes.length)

    val built = with(Program("built")) {
        add(Cmd.Push(1))
        add(Cmd.Unknown("zap"))
        this
    }
    println(built.render())

    val described = Program("x").apply {
        notes = "from apply"
        add(Cmd.Mul)
    }
    println("${described.name} ${described.notes} ${described.commands}")

    println(tokenize("a+b*(c-1)"))
    println(tokenize("   "))
    println(run(listOf(Cmd.Push(3), Cmd.Push(4), Cmd.Mul, Cmd.Push(5), Cmd.Add)))
    println(Cmd.Pop() == Cmd.Pop(1))
    println(Cmd.Push(2).hashCode() == Cmd.Push(2).hashCode())
}
