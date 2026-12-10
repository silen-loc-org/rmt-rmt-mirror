// Shape of a tiny geometry library: an abstract base, an object expression and a companion extension.
import java.util.LinkedList

interface Named {
    val name: String
        get() = "unnamed"
}

interface Scalable {
    fun scale(k: Double): Scalable
}

abstract class Shape(val id: Int) : Named {
    abstract fun area(): Double

    open fun describe(): String = "%s#%d area=%.2f".format(name, id, area())

    companion object {
        private var created = 0

        fun nextId(): Int = ++created

        fun total(shapes: List<Shape>): Double = shapes.sumOf { it.area() }
    }
}

fun Shape.Companion.lineCount(shapes: List<Shape>): Int = shapes.size * 2

class Rect(val w: Double, val h: Double) : Shape(nextId()), Scalable {
    override val name: String = "rect"

    init {
        require(w >= 0 && h >= 0) { "negative side" }
    }

    override fun area(): Double = w * h

    override fun scale(k: Double): Scalable = Rect(w * k, h * k)
}

class Circle(val r: Double) : Shape(nextId()) {
    override fun area(): Double = Math.PI * r * r

    override fun describe(): String = "circle r=$r " + super.describe()
}

class Square(side: Double) : Shape(nextId()), Scalable {
    private val rect = Rect(side, side)

    override fun area(): Double = rect.area()

    override fun scale(k: Double): Scalable = Square(rect.w * k)

    override val name: String
        get() = "square"
}

fun counterOf(start: Int): Iterator<Int> = object : Iterator<Int>, Named {
    private var n = start
    override val name: String = "counter"
    override fun hasNext(): Boolean = n < start + 4
    override fun next(): Int = n++
}

fun main() {
    val shapes = LinkedList<Shape>()
    shapes.add(Rect(2.0, 3.5))
    shapes.addFirst(Circle(1.0))
    shapes.add(Square(1.5))
    shapes.add(Rect(4.0, 0.25))

    for (s in shapes) println(s.describe())
    println("total=%.3f".format(Shape.total(shapes)))
    println("lines=${Shape.lineCount(shapes)}")

    val scaled = shapes.filterIsInstance<Scalable>().map { it.scale(2.0) }
    println(scaled.size)
    val big = scaled.filterIsInstance<Rect>().map { it.area() }
    println(big)

    val it = counterOf(10)
    val seen = mutableListOf<Int>()
    while (it.hasNext()) seen += it.next()
    println(seen)
    println(object : Named {}.name)

    val named = listOf<Named>(Rect(1.0, 1.0), Circle(0.5), counterOf(0).let { object : Named {} })
    println(named.map { it.name })

    val first = shapes.first
    val last = shapes.last
    println("${first.id} ${last.id} ${first.name} ${last.name}")
    println(shapes.indexOfFirst { it is Circle })
    println(shapes.count { it.area() > 2.0 })
    println(Shape.nextId())
    val rounded = shapes.map { Math.round(it.area() * 10) / 10.0 }
    println(rounded)
    println(rounded.maxOrNull())
    println(Rect(3.0, 3.0).takeIf { it.area() > 8.0 }?.describe())
    println(Rect(1.0, 2.0).takeUnless { it.area() > 8.0 }?.describe())
}
