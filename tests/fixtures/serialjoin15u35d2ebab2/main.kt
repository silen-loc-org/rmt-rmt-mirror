fun g(c: Boolean, x: Long) {
    val v: java.io.Serializable = if (c) StringBuilder().append("a") else x.toLong()
    println(v)
}

fun k(c: Boolean, x: Long): java.io.Serializable {
    val v: java.io.Serializable = if (c) StringBuilder().append("a") else x.toLong()
    return v
}

fun main() {
    g(false, 2L)
    println(k(true, 3L))
}
