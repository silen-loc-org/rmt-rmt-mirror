interface Greeter {
    val name: String
    fun greet(times: Int): String = name.repeat(times)
    fun plain(): String = "plain"
    fun label(prefix: String, count: Long): String = prefix + name + count
}

class G(override val name: String) : Greeter

fun main(args: Array<String>) {
    println(G("a").greet(2))
    println(G("b").plain())
    println(G("c").label("x", 3L))
}
