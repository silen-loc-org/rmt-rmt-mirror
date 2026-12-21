fun pick(c: Boolean) {
    val y = if (c) { Unit } else { println(1) }
    println(y)
}

fun pickThen(c: Boolean) {
    val y = if (c) { println(0) } else { Unit }
    println(y)
}

fun each(routes: List<String>) {
    routes.forEach { route ->
        if (route.isEmpty()) println(1) else println(2)
    }
}

fun main() {
    pick(true)
    pick(false)
    pickThen(true)
    pickThen(false)
    each(listOf("a", ""))
}
