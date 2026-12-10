// Generics with variance: out and in projections, star projections, and a copy between lists.
interface Source<out T> {
    fun next(): T
    fun hasNext(): Boolean
}

interface Sink<in T> {
    fun put(item: T)
}

class CountingSource(private val limit: Int) : Source<Int> {
    private var current = 0

    override fun next(): Int = current++

    override fun hasNext(): Boolean = current < limit
}

class Printer<T>(private val label: String) : Sink<T> {
    private val seen = mutableListOf<String>()

    override fun put(item: T) {
        seen.add("$label:$item")
    }

    fun dump(): String = seen.joinToString(";")
}

fun <T> pump(src: Source<T>, sink: Sink<T>): Int {
    var n = 0
    while (src.hasNext()) {
        sink.put(src.next())
        n++
    }
    return n
}

fun describeAll(items: List<*>): String =
    items.joinToString(prefix = "<", postfix = ">") { it?.toString() ?: "null" }

fun <T> copyInto(from: List<T>, to: MutableList<in T>) {
    for (x in from) to.add(x)
}

open class Animal(val name: String) {
    override fun toString(): String = "Animal($name)"
}

class Dog(name: String) : Animal(name) {
    override fun toString(): String = "Dog($name)"
}

class Box<out T>(val value: T) {
    fun map(f: (T) -> Int): Int = f(value)
}

fun totalLength(boxes: List<Box<String>>): Int = boxes.sumOf { it.map { s -> s.length } }

fun feedAnimals(sink: Sink<Animal>, dogs: List<Dog>) {
    for (d in dogs) sink.put(d)
}

fun main() {
    val src = CountingSource(4)
    val printer = Printer<Int>("n")
    println("pumped=${pump(src, printer)}")
    println(printer.dump())

    println(describeAll(listOf(1, "two", null, 3.0)))
    println(describeAll(emptyList<Nothing>()))

    val target = mutableListOf<Any>("start")
    copyInto(listOf(1, 2, 3), target)
    copyInto(listOf("x"), target)
    println(target)

    val animalSink = Printer<Animal>("pet")
    feedAnimals(animalSink, listOf(Dog("rex"), Dog("fido")))
    println(animalSink.dump())

    val boxes: List<Box<String>> = listOf(Box("alpha"), Box("be"), Box(""))
    println("total=${totalLength(boxes)}")

    val animals: List<Animal> = listOf(Dog("a"), Animal("b"))
    println(animals.map { it.name })

    val anyBox: Box<Any> = Box(42)
    println(anyBox.value)
}
