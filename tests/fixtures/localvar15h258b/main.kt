fun localClassDemo(base: Int): List<String> {
    var bumps = 0
    open class Shape(val label: String) {
        open fun area(): Int = base
    }
    class Square(val side: Int) : Shape("sq$side") {
        override fun area(): Int {
            bumps++
            return side * side + base
        }
    }
    val shapes = (1..3).map { Square(it) }
    val described = shapes.map { "${it.label}=${it.area()}" }
    return described + "bumps=$bumps"
}

fun lambdaSquares(scale: Int): Int {
    var count = 0
    open class Unit2(val n: Int) {
        open fun weight(): Int = scale + n
    }
    class Pair2(val m: Int) : Unit2(m * 2) {
        override fun weight(): Int {
            count += m
            return m + scale
        }
    }
    val squares = listOf(1, 2).map { Pair2(it) }
    return squares.sumOf { it.weight() } + count
}

fun nonInlineMake(base: Int): Int {
    var bumps = 0
    class S(val m: Int) {
        fun f(): Int {
            bumps++
            return m + base
        }
    }
    val make = { k: Int -> S(k).f() }
    return make(2) + make(3) + bumps
}

fun superCell(base: Int): Int {
    var bumps = 0
    open class O(val n: Int) {
        open fun f(): Int {
            bumps++
            return base + n
        }
    }
    class S(val m: Int) : O(m * 2) {
        override fun f(): Int = m + super.f()
    }
    val list = listOf(1, 2).map { S(it) }
    return list.sumOf { it.f() } + bumps
}

fun main() {
    println(localClassDemo(4))
    println(lambdaSquares(3))
    println(nonInlineMake(10))
    println(superCell(5))
}
