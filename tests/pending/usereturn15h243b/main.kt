class R(val n: String) : AutoCloseable {
    override fun close() {
        println("close $n")
    }
}

fun f(): String {
    R("a").use { a -> return "ok ${a.n}" }
}

fun main() {
    println(f())
}
