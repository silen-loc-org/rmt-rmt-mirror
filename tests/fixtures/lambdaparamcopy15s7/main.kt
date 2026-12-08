fun a(m: Map<String, String>) = m.map { e -> e.key }

fun b(m: Map<String, String>) = m.map { it.key }

fun c(xs: Array<String>) = xs.forEach { x -> println(x) }

fun d(m: Map<String, String>) = m.forEach { e -> println(e.key) }

fun e(m: Map<String, String>) = m.filter { e -> e.key == "a" }

fun f(xs: Array<String>) = xs.map { x -> x + "a" }
