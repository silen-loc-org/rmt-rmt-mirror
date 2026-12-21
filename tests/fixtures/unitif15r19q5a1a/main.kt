fun pick(c: Boolean) {
    val y = if (c) { Unit } else { println(1) }
    println(y)
}

fun pickPlain(c: Boolean) {
    val x = if (c) Unit else println(1)
    println(x)
}

fun pickThen(c: Boolean) {
    val y = if (c) { println(0) } else { Unit }
    println(y)
}

fun pickCalls(c: Boolean) {
    val y = if (c) { println(0) } else { println(1) }
    println(y)
}

fun each(routes: List<String>) {
    routes.forEach { route ->
        if (route.isEmpty()) println(1) else println(2)
    }
}

fun eachBlock(routes: List<String>): MutableList<String> {
    val out = mutableListOf<String>()
    routes.forEach { route ->
        if (route.isEmpty()) {
            out += "e"
        } else {
            out += route
        }
    }
    return out
}

fun main() {
    pick(true)
    pick(false)
    pickPlain(false)
    pickThen(true)
    pickCalls(false)
    each(listOf("a", ""))
    println(eachBlock(listOf("a", "")))
}
