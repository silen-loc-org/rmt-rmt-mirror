interface Shape {
    val sides: Int
    val label: String get() = "shape/$sides"
    fun area(): Double
    fun describe(): String = "$label area=${"%.1f".format(area())}"
}

interface Scalable {
    fun scale(f: Double): Shape
}

interface Printable {
    fun describe(): String = "printable"
}

abstract class Polygon(override val sides: Int) : Shape {
    protected abstract val edge: Double

    override val label: String get() = "poly$sides"

    override fun area(): Double = sides * edge * edge / (4 * Math.tan(Math.PI / sides))
}

class Square(override val edge: Double) : Polygon(4), Printable, Scalable {
    override val label: String get() = "square(" + super.label + ")"

    override fun describe(): String = super<Polygon>.describe() + " & " + super<Printable>.describe()

    override fun scale(f: Double): Shape = Square(edge * f)
}

class Triangle(override val edge: Double) : Polygon(3), Scalable {
    override fun scale(f: Double): Shape = Triangle(edge * f)
}

class Circle(val r: Double) : Shape, Printable {
    override val sides: Int get() = 0

    override fun area(): Double = Math.PI * r * r

    override val label: String get() = "circle"

    override fun describe(): String = super<Shape>.describe() + "+" + super<Printable>.describe()
}

class Labeled(private val inner: Shape, private val tag: String) : Shape by inner {
    override val label: String get() = "$tag:${inner.label}"
}

class Scaled(val base: Scalable, val factor: Double) : Scalable by base {
    override fun scale(f: Double): Shape = base.scale(f * factor)
}

fun total(shapes: List<Shape>): Double = shapes.sumOf { it.area() }

fun main() {
    val sq = Square(2.0)
    println(sq.label)
    println(sq.sides)
    println(sq.area())
    println(sq.describe())
    val tri = Triangle(3.0)
    println(tri.label)
    println("%.3f".format(tri.area()))
    println(tri.describe())
    val c = Circle(1.0)
    println(c.describe())
    println(c.label + " " + c.sides)
    val lab = Labeled(sq, "L")
    println(lab.label)
    println(lab.sides)
    println(lab.describe())
    println("%.2f".format(lab.area()))
    val shapes: List<Shape> = listOf(sq, tri, c, lab)
    println("%.4f".format(total(shapes)))
    println(shapes.map { it.label })
    val scaled = Scaled(Square(1.0), 3.0).scale(2.0)
    println(scaled.label)
    println(scaled.area())
    val s2 = scaled as? Scalable
    println(s2 == null)
    val printables = shapes.filterIsInstance<Printable>()
    println(printables.map { it.describe() })
    println(shapes.count { it is Scalable })
    val tri2 = Triangle(1.0).scale(4.0)
    println(tri2.label)
    println(tri2 is Polygon)
    println(Square(3.0).scale(0.5).describe())
}
