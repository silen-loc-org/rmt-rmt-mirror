// Upper bounds and where clauses: T : Shape, T.() -> Boolean receivers, T : CharSequence, subclass results.
interface Shape {
    val area: Int
}

open class Sq(val side: Int) : Shape {
    override val area: Int get() = side * side
}

class Cube(side: Int) : Sq(side) {
    val volume: Int get() = area * side
}

fun <T : Shape> totalArea(xs: List<T>): Int {
    var t = 0
    for (x in xs) t += x.area
    return t
}

fun <T> sumWhere(xs: List<T>, p: T.() -> Boolean): Int where T : Shape {
    var s = 0
    for (x in xs) if (x.p()) s += x.area
    return s
}

fun <T> lenOf(x: T): Int where T : CharSequence = x.length * 2

fun <T : Shape> biggest(xs: List<T>): T = xs.maxBy { it.area }

fun main() {
    println(totalArea(listOf(Sq(2), Sq(3))))
    val cubes = listOf(Cube(2), Cube(4))
    println(totalArea(cubes))
    println(cubes.map { it.volume })
    println(sumWhere(listOf(Sq(1), Sq(5), Cube(2))) { area > 3 })
    println(lenOf("hello"))
    println(lenOf(StringBuilder("ab")))
    println(biggest(cubes).side)
    val s: Shape = Sq(6)
    println(s.area + 1)
    println(biggest(listOf(Sq(3), Cube(1))).side * 2)
}
