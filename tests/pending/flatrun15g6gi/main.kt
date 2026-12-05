fun e1(xs: List<String>): List<String> = xs.flatMap { x -> x.split(",").run { map { it } } }
fun e2(xs: List<String>): List<String> = xs.flatMap { x -> x.split(",").map { it } }
fun e3(xs: List<String>): List<String> = xs.flatMap { x ->
    x.split(",").run {
        map { it }
    }
}
