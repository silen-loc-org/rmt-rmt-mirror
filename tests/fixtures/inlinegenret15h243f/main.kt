inline fun <T> id(f: () -> T): T {
    return f()
}

inline fun <T> idE(f: () -> T): T = f()

inline fun <T> pass(f: () -> T): T {
    val r = f()
    return r
}

fun s1(): String {
    return id { "v" + "w" }
}

fun s2(): String {
    return idE { "v" + "w" }
}

fun s3(): String {
    return pass { "p" + "q" }
}

fun i1(): Int {
    return id { 1 + 2 }
}

fun i2(): Int {
    return id<Int> { 40 }
}

fun n1(): String {
    id { return "x" }
}

fun main() {
    println(s1())
    println(s2())
    println(s3())
    println(i1())
    println(i2())
    println(n1())
}
