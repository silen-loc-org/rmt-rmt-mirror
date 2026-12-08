class Greeter @JvmOverloads constructor(val name: String, val greeting: String = "hi") {
    fun say(): String = greeting + " " + name
}

fun shout(text: String, loud: Boolean = true): String = if (loud) text.uppercase() else text

fun main() {
    println(Greeter("bob").say())
    println(shout("x"))
}
