open class Animal(val name: String) {
    open fun sound(): String = "..."
    fun intro(): String = "I am $name"
}

class Dog(name: String) : Animal(name) {
    override fun sound(): String = "Woof"
    fun loud(): String = super.sound()
}

fun main() {
    println(Dog("Rex").sound())
    println(Dog("Rex").intro())
    println(Dog("Rex").loud())
}
