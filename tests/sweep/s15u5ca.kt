// Row 15u5c: a Byte, Short, Char or other primitive in a template with other parts (`append` overloads).
fun main() {
    val b: Byte = -3
    val s: Short = 7
    val c: Char = 'q'
    val l: Long = 5L
    val f: Float = 1.5f
    val d: Double = 2.5
    val z: Boolean = true
    println("x $b y")
    println("x $s y")
    println("x $c y")
    println("x $l y")
    println("x $f y")
    println("x $d y")
    println("x $z y")
    println("x ${b + 1} y")
    println("x ${s + 1} and ${b.toInt()} y")
}
