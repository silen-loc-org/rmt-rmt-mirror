class Stack2<T> {
    private val data = ArrayList<T>()
    fun push(v: T): Stack2<T> {
        data.add(v)
        return this
    }
    fun pop(): T = data.removeAt(data.size - 1)
    fun peekOrNull(): T? = data.lastOrNull()
    val size: Int get() = data.size
    fun isEmpty(): Boolean = data.isEmpty()
}

class Interp(private val vars: MutableMap<String, Long> = HashMap()) {
    private val stack = Stack2<Long>()

    fun run(program: String): List<String> {
        val out = mutableListOf<String>()
        for (raw in program.split(';')) {
            val line = raw.trim()
            if (line.isEmpty()) continue
            val parts = line.split(' ')
            try {
                exec(parts, out)
            } catch (e: InterpError) {
                out.add("error(${e.code}): ${e.message}")
            }
        }
        return out
    }

    private fun exec(parts: List<String>, out: MutableList<String>) {
        when (parts[0]) {
            "push" -> stack.push(parts[1].toLong())
            "add", "mul", "sub" -> {
                val b = pop()
                val a = pop()
                stack.push(
                    when (parts[0]) {
                        "add" -> a + b
                        "mul" -> a * b
                        else -> a - b
                    }
                )
            }
            "store" -> vars[parts[1]] = pop()
            "load" -> stack.push(vars[parts[1]] ?: throw InterpError(2, "no var ${parts[1]}"))
            "print" -> out.add(stack.peekOrNull()?.toString() ?: "<empty>")
            else -> throw InterpError(1, "unknown op ${parts[0]}")
        }
    }

    private fun pop(): Long {
        if (stack.isEmpty()) throw InterpError(3, "stack underflow")
        return stack.pop()
    }
}

class InterpError(val code: Int, message: String) : RuntimeException(message)

fun main() {
    val vm = Interp()
    val prog = """
        push 6; push 7; mul; print;
        store x; load x; load x; add; print;
        push 100; load x; sub; print;
        frob 1;
        load nope;
        add;
        push 1; push 2; push 3; print
    """.trimIndent().replace('\n', ';')
    for (line in vm.run(prog)) println(line)
    println(vm.run("push 9; print"))
    println(vm.run("push 5; push 4; store a; store b; print"))

    val sb = StringBuilder()
    for (i in 1..4) {
        sb.append(i).append(if (i % 2 == 0) "e" else "o")
        if (i < 4) sb.append(',')
    }
    println(sb)
    println(sb.reverse())
    sb.setLength(3)
    sb.insert(0, "<<").append(">>")
    println(sb.toString() + " " + sb.indexOf("e"))
    println(Stack2<String>().push("a").push("b").pop() + Stack2<String>().size)
}
