inline fun <T> wrap(f: () -> T): T {
    try {
        return f()
    } finally {
        println("fin")
    }
}

inline fun <T> id(f: () -> T): T {
    return f()
}

fun w1(): String {
    return wrap { "v" + "w" }
}

fun w2(): Int {
    return wrap { 40 + 2 }
}

fun w4(): Int {
    return wrap<Int> { 7 } * 2
}

fun u1(): String {
    return id { "u" + "1" }
}

fun main() {
    println(w1())
    println(w2())
    println(w4())
    println(u1())
}
