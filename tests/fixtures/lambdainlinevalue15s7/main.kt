fun c(xs: List<String>, ys: List<String>) = xs.map { x -> ys.map { x + it } }

fun d(xs: List<String>, ys: List<String>) = xs.map { x ->
    ys.map { x + it }
}

fun e(xs: List<String>, ys: List<String>) = xs.map { x -> ys.map { x + it }.size }

fun f(xs: List<String>, ys: List<String>) = xs.forEach { x -> ys.map { x + it } }
