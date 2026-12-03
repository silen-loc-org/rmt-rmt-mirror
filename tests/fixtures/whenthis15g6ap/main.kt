open class Base(val n: Int)

class Sub(val label: String) : Base(1)

fun Base.plus2(extra: Int): Base = when (this) {
    is Sub -> Sub(label = "sub")
    else -> Base(n + extra)
}

fun Base.kind(): String = when (this) {
    is Sub -> "sub"
    else -> "base"
}

fun main() {
    println(Sub("x").kind())
    println(Base(2).plus2(3).n)
}
