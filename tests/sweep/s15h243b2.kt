inline fun guardedU(block: () -> Unit) {
    try {
        block()
    } finally {
        println("guard finally")
    }
}

inline fun guardedN(block: () -> Unit) {
    try {
        try {
            block()
        } finally {
            println("inner finally")
        }
    } finally {
        println("outer finally")
    }
}

inline fun <T> wrapT(f: () -> T): T {
    try {
        return f()
    } finally {
        println("fin")
    }
}

fun f1(): String {
    guardedU { return "user" }
    return "after"
}

fun f2(): String {
    guardedN { return "nested" }
    return "after"
}

fun f3(): String {
    return wrapT { "v" + "w" }
}

fun f4(): Int {
    return wrapT { 40 + 2 }
}

fun f5(): String {
    guardedU { println("in f5") }
    return "f5"
}

fun main() {
    println(f1())
    println(f2())
    println(f3())
    println(f4())
    println(f5())
}
