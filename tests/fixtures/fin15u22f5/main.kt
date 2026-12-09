fun n(a: Int): Int {
    try {
        try {
            if (a > 1) return 10
        } finally {
            println("in")
        }
        if (a > 0) return 20
    } finally {
        println("out")
    }
    return 30
}

fun main() {
    println(n(2))
    println(n(1))
    println(n(0))
}
