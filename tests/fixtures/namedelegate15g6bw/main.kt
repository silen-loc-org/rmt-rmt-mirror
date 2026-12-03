interface Greeter {
    fun greet(): String
    fun count(): Int
}

class Plain : Greeter {
    override fun greet(): String = "plain"
    override fun count(): Int = 1
}

class Decorated(private val inner: Greeter, val storage: String) : Greeter by inner {
    override fun greet(): String = storage + greet()
}

fun main() {
    println(Decorated(Plain(), "a").greet())
    println(Decorated(Plain(), "a").count())
}
