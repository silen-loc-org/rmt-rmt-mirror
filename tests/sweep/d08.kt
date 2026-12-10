// `in` and `out` projections: producers, consumers and a generic copy between them.
interface Source<out T> {
    fun next(): T?
    fun peekAll(): List<T>
}

interface Sink<in T> {
    fun accept(item: T): Boolean
}

class Queue<T>(items: List<T>) : Source<T>, Sink<T> {
    private val buf = ArrayDeque(items)
    override fun next(): T? = if (buf.isEmpty()) null else buf.removeFirst()
    override fun peekAll(): List<T> = buf.toList()
    override fun accept(item: T): Boolean {
        buf.addLast(item)
        return buf.size < 6
    }
}

class PrintingSink<in T>(private val tag: String) : Sink<T> {
    override fun accept(item: T): Boolean {
        println("$tag <- $item")
        return true
    }
}

fun <T> copyAll(src: Source<T>, dst: Sink<T>): Int {
    var n = 0
    while (true) {
        val item = src.next() ?: break
        if (!dst.accept(item)) break
        n++
    }
    return n
}

fun <T> firstOf(src: Source<T>): T? = src.peekAll().firstOrNull()

fun sumOfAll(xs: Source<Number>): Double = xs.peekAll().sumOf { it.toDouble() }

fun fillFrom(dst: Sink<Int>, values: List<Int>) {
    for (v in values) dst.accept(v)
}

fun describeSink(s: Sink<Any?>): String = "sink:" + s.accept(null).toString()

open class Animal(val name: String) {
    override fun toString(): String = "Animal($name)"
}

class Dog(name: String) : Animal(name)

fun main() {
    val ints = Queue(listOf(1, 2, 3))
    println(ints.peekAll())
    println(firstOf(ints))
    println(ints.next())
    println(ints.accept(9))
    val printer = PrintingSink<Int>("int")
    println(copyAll(ints, printer))
    println(ints.peekAll())

    val numbers: Source<Number> = Queue<Int>(listOf(4, 5))
    println(sumOfAll(numbers))
    val doubles: Source<Number> = Queue(listOf(0.5, 1.25))
    println(sumOfAll(doubles))
    println(numbers.peekAll())

    val animals = Queue<Animal>(listOf(Animal("cat")))
    val dogs: Source<Dog> = Queue(listOf(Dog("rex"), Dog("fido")))
    println(copyAll(dogs, animals))
    println(animals.peekAll())
    val generalSink: Sink<Dog> = object : Sink<Animal> {
        override fun accept(item: Animal): Boolean {
            println("animal sink got ${item.name}")
            return true
        }
    }
    println(copyAll(dogs, generalSink))

    val anySink = PrintingSink<Any?>("any")
    anySink.accept(null)
    anySink.accept(listOf(1, null))
    anySink.accept(Triple(1, 'x', true))
    anySink.accept(2.5f)
    println(describeSink(Queue<Any?>(emptyList())))

    val chars = Queue(listOf('a', 'b'))
    println(copyAll(chars, Queue<Char>(emptyList())))
    println(firstOf(chars))
    val booleans: Source<Boolean> = Queue(listOf(true, false))
    println(booleans.peekAll().map { !it })
    val longs = Queue(listOf(1L shl 40, -3L))
    println(longs.peekAll())
    fillFrom(Queue(emptyList()), listOf(7, 8))
    val sinkOfInts: Sink<Int> = Queue(listOf(0))
    fillFrom(sinkOfInts, listOf(1, 2))
    println(sinkOfInts is Queue<*>)
    println(firstOf(Queue<String?>(listOf(null, "b"))))
}
