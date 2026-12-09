// Abstract classes with a template method, open overrides, super calls, and companion factories.
abstract class Report(val title: String) {
    fun render(): String = buildString {
        append(header())
        for (line in body()) append("\n  ").append(line)
        append(footer())
    }

    protected open fun header(): String = "== $title =="
    protected abstract fun body(): List<String>
    protected open fun footer(): String = ""
}

class SalesReport(private val amounts: List<Int>) : Report("sales") {
    override fun body(): List<String> = amounts.mapIndexed { i, a -> "item ${i + 1}: $a" }
    override fun footer(): String = "\ntotal ${amounts.sum()}"
}

open class Animal(val kind: String) {
    open fun sound(): String = "..."
    open val legs: Int = 4
    override fun toString(): String = "$kind(${sound()}, legs=$legs)"

    companion object {
        fun of(name: String): Animal = when (name) {
            "dog" -> Dog()
            "bird" -> Bird()
            else -> Animal(name)
        }
    }
}

open class Dog : Animal("dog") {
    override fun sound(): String = "woof"
}

class Bird : Animal("bird") {
    override fun sound(): String = super.sound() + "tweet"
    override val legs: Int = 2
}

class Puppy : Dog() {
    override fun sound(): String = super.sound().uppercase()
}

fun main() {
    println(SalesReport(listOf(5, 12, 7)).render())
    println(object : Report("empty") {
        override fun body(): List<String> = emptyList()
    }.render())
    val zoo = listOf("dog", "bird", "cat").map { Animal.of(it) }
    println(zoo)
    println(zoo.sumOf { it.legs })
    println(Puppy())
    println(Puppy() is Dog)
    val a: Animal = Bird()
    println(a.legs + a.kind.length)
    println(zoo.filterIsInstance<Dog>().size)
}
