import java.io.Closeable

class R(val n: String) : AutoCloseable {
    override fun close() {
        println("close $n")
    }
}

class C(val n: String) : Closeable {
    override fun close() {
        println("closeable $n")
    }
}

fun single(): String {
    R("a").use { a -> return "ok ${a.n}" }
}

fun inIf(fail: Boolean): String {
    R("b").use { b ->
        if (fail) return "early ${b.n}"
        println("late")
    }
    return "end"
}

fun nested(): String {
    R("c").use { c ->
        R("d").use { d ->
            return "ok ${c.n}${d.n}"
        }
    }
}

fun closeable(): Int {
    return C("e").use { e -> return e.n.length }
}

fun unitReturn() {
    R("f").use { f ->
        println("in ${f.n}")
        return
    }
}

fun throwing(): String {
    return R("g").use { g ->
        if (g.n.length == 1) throw IllegalStateException("boom ${g.n}")
        return "never"
    }
}

fun main() {
    println(single())
    println(inIf(true))
    println(inIf(false))
    println(nested())
    println(closeable())
    unitReturn()
    println("after unit")
    try {
        println(throwing())
    } catch (e: IllegalStateException) {
        println("caught ${e.message}")
    }
}
