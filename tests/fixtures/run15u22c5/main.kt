// `run` on a primitive receiver in a statement or a `val` initializer: a literal, an `Int`, `Long`, `Double`
// local. Each shape is its own function: kotlinc reuses no slot across two inlined blocks of one method here.
fun literalThis() {
    5.run { this + 1 }
}

fun literalValue() {
    val r1 = 5.run { this * 3 }
    println(r1)
}

fun intLocalPrint() {
    val xi = 5
    xi.run { println(this) }
}

fun intLocalValue() {
    val xi = 5
    val r2 = xi.run { this + 1 }
    println(r2)
}

fun longLocal() {
    val xl = 3L
    xl.run { println(this + 1L) }
}

fun longLocalValue() {
    val xl = 3L
    val r3 = xl.run { this * 2L }
    println(r3)
}

fun doubleLocal() {
    val xd = 2.5
    xd.run { println(this * 2) }
}

fun doubleLocalValue() {
    val xd = 2.5
    val r4 = xd.run { this + 0.5 }
    println(r4)
}

fun literalDouble() {
    2.5.run { println(this) }
}

fun literalLong() {
    val r5 = 9.run { toLong() + 1L }
    println(r5)
}

fun literalUnit() {
    7.run { println("u") }
}

fun intLocalThis() {
    val xi = 6
    val r6 = xi.run { this }
    println(r6)
}

fun main() {
    literalThis()
    literalValue()
    intLocalPrint()
    intLocalValue()
    longLocal()
    longLocalValue()
    doubleLocal()
    doubleLocalValue()
    literalDouble()
    literalLong()
    literalUnit()
    intLocalThis()
}
