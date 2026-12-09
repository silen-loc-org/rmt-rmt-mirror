fun g(c: Boolean): Unit {
    val w = if (c) Unit else Unit
    println(w)
}

fun pick(c: Boolean): Unit = if (c) Unit else Unit

fun then(c: Boolean) {
    val w = if (c) println(1) else Unit
    println(w)
}

fun otherwise(c: Boolean) {
    val w = if (c) Unit else println(2)
    println(w)
}

fun main() {
    g(true)
    println(pick(true))
    then(true)
    otherwise(false)
}
