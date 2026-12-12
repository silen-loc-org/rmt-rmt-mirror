enum class St { X, Y, Z }

class Box(val s: St?)

fun get(v: St?): St? = v

fun one(before: St?): Int {
    val next: Int = when (before) {
        St.X -> 1
        else -> 2
    }
    return next
}

fun several(before: St?): Int {
    return when (before) {
        St.X, St.Y -> 1
        St.Z -> 3
        else -> 2
    }
}

fun withNull(before: St?): Int {
    return when (before) {
        St.X -> 1
        null -> 5
        else -> 2
    }
}

fun statement(before: St?) {
    when (before) {
        St.Z -> println("z")
        else -> println("other")
    }
}

fun statementNull(before: St?) {
    when (before) {
        St.X -> println("x")
        St.Y -> println("y")
        St.Z -> println("z")
        null -> println("null")
    }
}

fun property(b: Box): Int {
    return when (b.s) {
        St.X -> 1
        else -> 2
    }
}

fun callResult(v: St?): Int {
    return when (get(v)) {
        St.X -> 1
        else -> 2
    }
}

fun main() {
    println(one(St.X))
    println(one(null))
    println(several(null))
    println(several(St.Z))
    println(several(St.Y))
    println(withNull(null))
    println(withNull(St.X))
    println(withNull(St.Z))
    statement(null)
    statement(St.Z)
    statementNull(null)
    statementNull(St.Y)
    println(property(Box(null)))
    println(property(Box(St.X)))
    println(callResult(null))
    println(callResult(St.X))
}
