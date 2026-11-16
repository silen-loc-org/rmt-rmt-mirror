interface Named {
    fun name(): String
}

class Dog : Named {
    override fun name(): String = "dog"
}

fun main() {
    val n: Named = Dog()
    println(n.name())
    println(Dog().name())
}
