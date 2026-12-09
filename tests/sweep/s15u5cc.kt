// Row 15u5c: call results of each primitive type in a template, single and with other parts.
fun gb(): Byte = -3
fun gs(): Short = 7
fun gc(): Char = 'q'
fun gl(): Long = 5L
fun gf(): Float = 1.5f
fun gd(): Double = 2.5
fun gz(): Boolean = true
fun gns(): String? = null
fun main() {
    println("x ${gb()} y")
    println("x ${gs()} y")
    println("x ${gc()} y")
    println("x ${gl()} y")
    println("x ${gf()} y")
    println("x ${gd()} y")
    println("x ${gz()} y")
    println("x ${gns()} y")
    println("${gb()}")
    println("${gs()}")
    println("${gc()}")
    println("${gl()}")
    println("${gf()}")
    println("${gd()}")
    println("${gz()}")
    println("x ${'k'} ${"one"} y")
}
