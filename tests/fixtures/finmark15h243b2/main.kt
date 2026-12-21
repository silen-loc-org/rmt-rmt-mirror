inline fun guardedU(block: () -> Unit) {
    try {
        block()
    } finally {
        println("guard finally")
    }
}

inline fun <T> wrap(f: () -> T): T {
    try {
        return f()
    } finally {
        println("fin")
    }
}

fun g1(): String {
    return wrap { "v" }
}

fun g2(): Int {
    return wrap { 40 + 2 }
}

fun q(): String {
    try {
        return "x"
    } finally {
        println("q fin")
    }
}

fun h(x: Int): String {
    try {
        if (x > 0) return "pos"
        println("body")
    } finally {
        println("h fin")
    }
    return "end"
}

fun u() {
    guardedU { println("in u") }
}

fun main() {
    println(g1())
    println(g2())
    println(q())
    println(h(1))
    println(h(0))
    u()
}
