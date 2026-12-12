enum class St { X, Y, Z }

class Box(val s: St?)

fun get(): St? = null

fun f(before: St?): Int {
    val next: Int = when (before) {
        St.X -> 1
        else -> 2
    }
    return next
}

fun g(before: St?) {
    when (before) {
        St.X -> println("x")
        else -> println("other")
    }
}

fun h(before: St?): Int {
    return when (before) {
        St.X, St.Y -> 1
        St.Z -> 3
        else -> 2
    }
}

fun k(before: St?): Int {
    return when (before) {
        St.X -> 1
        null -> 5
        else -> 2
    }
}

fun m(before: St?): Int {
    return when (before) {
        St.X -> 1
        St.Y -> 4
        null -> 5
        else -> 2
    }
}

fun n2(before: St?) {
    when (before) {
        St.X -> println("x")
        St.Y -> println("y")
        St.Z -> println("z")
        null -> println("null")
    }
}

fun n3(b: Box): Int {
    return when (b.s) {
        St.X -> 1
        else -> 2
    }
}

fun n4(): Int {
    return when (get()) {
        St.X -> 1
        else -> 2
    }
}

fun n5(before: St?): Int {
    return when (before) {
        null -> 1
        St.X -> 3
        else -> 2
    }
}

fun n6(before: St?): Int {
    return when (before) {
        St.X -> 1
        St.Y -> 2
        St.Z -> 3
        null -> 4
    }
}

fun n8(before: St?): Int {
    return when (before) {
        St.X, null -> 1
        else -> 2
    }
}

fun n7(before: St?) {
    when (before) {
        St.X -> println("x")
        null -> println("null")
        else -> println("other")
    }
}

fun main() {
    println(f(St.X))
    println(f(null))
    g(null)
    println(h(null))
    println(k(null))
    println(m(null))
    n2(null)
    println(n3(Box(null)))
    println(n4())
    println(n5(null))
    println(n6(null))
    n7(null)
}
