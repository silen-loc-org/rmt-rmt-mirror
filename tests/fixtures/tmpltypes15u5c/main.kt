fun gb(): Byte = -3
fun gs(): Short = 7
fun gc(): Char = 'q'
fun gl(): Long = 5L
fun gf(): Float = 1.5f
fun gd(): Double = 2.5
fun gz(): Boolean = true
fun gi(): Int = 4
fun gns(): String? = null

fun main() {
    val b: Byte = -3
    val s: Short = 7
    val c: Char = 'q'
    val i: Int = 4
    val l: Long = 5L
    val f: Float = 1.5f
    val d: Double = 2.5
    val z: Boolean = true
    val a: Any = "any"
    val str: String? = null
    val arr = intArrayOf(1)
    val name = "tag"
    println("x $b y")
    println("x $s y")
    println("x $c y")
    println("x $i y")
    println("x $l y")
    println("x $f y")
    println("x $d y")
    println("x $z y")
    println("x $a y")
    println("x $str y")
    println("x ${arr.size} y")
    println("$b")
    println("$s")
    println("$c")
    println("$i")
    println("$l")
    println("$f")
    println("$d")
    println("$z")
    println("$a")
    println("$str")
    println("${b + 1}")
    println("x ${s + 1} y")
    println("x ${b.toInt()} y")
    println("x ${gb()} y")
    println("x ${gs()} y")
    println("x ${gc()} y")
    println("x ${gl()} y")
    println("x ${gf()} y")
    println("x ${gd()} y")
    println("x ${gz()} y")
    println("x ${gi()} y")
    println("x ${gns()} y")
    println("${gb()}")
    println("${gs()}")
    println("${gc()}")
    println("${gl()}")
    println("${gf()}")
    println("${gd()}")
    println("${gz()}")
    println("${gi()}")
    println("x ${'k'} ${"one"} y")
    println("x ${name} ${b} ${c} y")
    println("x ${'k'} y")
}
