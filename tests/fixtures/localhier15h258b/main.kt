fun shapes(scale: Int): List<String> {
    val bonus = scale + 1
    open class Shape(val label: String) {
        open fun area(): Int = 2
    }
    open class Square(val side: Int) : Shape("sq$side") {
        override fun area(): Int = side * side * 3
    }
    class Cube(val edge: Int) : Shape("cube") {
        override fun area(): Int = edge + bonus
    }
    class Tall(val h: Int) : Square(h + 1) {
        override fun area(): Int = h * 100 + super.area()
    }
    val squares = (1..3).map { Square(it) }
    val described = squares.map { "${it.label}=${it.area()}" }
    val direct = Cube(4)
    return described + "${direct.label}=${direct.area()}" + "tall=${Tall(2).area()}"
}

fun chain(): Int {
    open class Base(val n: Int) {
        open fun value(): Int = n
    }
    open class Mid(val m: Int) : Base(m + 1) {
        override fun value(): Int = m * 10
    }
    class Leaf(val k: Int) : Mid(k * 2) {
        override fun value(): Int = k + super.value()
    }
    val leaves = listOf(1, 2).map { Leaf(it) }
    return leaves.sumOf { it.value() } + Base(7).value()
}

fun main() {
    println(shapes(5))
    println(chain())
}
