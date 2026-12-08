interface Greeter {
    fun greet(): String
}

interface Runner {
    fun run()
}

fun make(prefix: String, tag: String): Greeter = object : Greeter {
    override fun greet(): String = with(tag) { prefix + this }
}

fun runner(prefix: String, tag: String): Runner = object : Runner {
    override fun run() = with(tag) {
        println(prefix + this)
    }
}

fun main() {
    println(make("a", "b").greet())
    runner("c", "d").run()
}
