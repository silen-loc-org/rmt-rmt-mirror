interface Greeter {
    fun name(): String
    fun greet(): String = "hi " + name()
}

class Dog : Greeter {
    override fun name(): String = "dog"
}

fun main() {
    println(Dog().greet())
}
