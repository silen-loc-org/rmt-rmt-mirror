inline fun firstBig(xs: IntArray): Int {
    for (x in xs) {
        if (x > 2) return x
    }
    return -1
}

fun voidForEach(xs: IntArray) {
    try {
        xs.forEach { if (it > 2) return }
    } finally {
        println("void")
    }
}

fun valueForEach(xs: IntArray): Int {
    try {
        xs.forEach { if (it > 2) return it * 10 }
    } finally {
        println("value")
    }
    return 0
}

fun innerReturn(xs: IntArray): Int {
    try {
        return firstBig(xs) + 1
    } finally {
        println("inner")
    }
}

fun labelled(xs: IntArray): Int {
    var total = 0
    xs.forEach { x ->
        try {
            if (x > 1) return@forEach
            total += x
        } finally {
            println("lab$x")
        }
    }
    return total
}

fun boxedResult(n: Int): Int? {
    try {
        if (n > 0) return n
        println("body")
    } finally {
        println("fin")
    }
    return null
}

fun anyResult(n: Int): Any {
    try {
        if (n > 0) return "s"
        return n
    } finally {
        println("any")
    }
}

fun main() {
    voidForEach(intArrayOf(1, 2, 3))
    voidForEach(intArrayOf(1))
    println(valueForEach(intArrayOf(1, 2, 3)))
    println(valueForEach(intArrayOf(1)))
    println(innerReturn(intArrayOf(1, 3)))
    println(labelled(intArrayOf(1, 2, 3)))
    println(boxedResult(2))
    println(boxedResult(0))
    println(anyResult(0))
    println(anyResult(1))
}
