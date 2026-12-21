fun pick(c: Boolean): Unit = if (c) { Unit } else { Unit }
fun pick2(c: Boolean) { if (c) { Unit } else { Unit } }
fun main() {
    val c = System.currentTimeMillis() > 0
    val w = if (c) { Unit } else { Unit }
    val v = if (c) Unit else { Unit }
    println(w)
    println(v)
    pick(c)
    pick2(c)
    println(pick(!c))
    println("done")
}
