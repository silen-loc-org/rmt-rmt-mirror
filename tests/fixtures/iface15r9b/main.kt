interface Named {
    val name: String
    fun greet(): String = "hi " + name
}

interface Loud : Named {
    fun shout(): String = greet().uppercase()
}

class Person(override val name: String) : Loud

fun main() {
    val p = Person("ann")
    println(p.greet())
    println(p.shout())
}
