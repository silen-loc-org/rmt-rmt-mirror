interface Greeter {
    fun greet(): String
    fun count(): Int
}

class Plain : Greeter {
    override fun greet(): String = "plain"
    override fun count(): Int = 1
}

fun Greeter.decorated(storage: String, times: Int): Greeter =
    object : Greeter by this {
        override fun greet(): String = storage + greet()
        override fun count(): Int = times + count()
    }

fun main() {
    println(Plain().decorated("a", 2).greet())
    println(Plain().decorated("a", 2).count())
}
