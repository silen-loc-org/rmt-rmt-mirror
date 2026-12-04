package p

class Lens(val n: Int, val f: () -> List<String>)

fun h(a: String, l: Lens, b: String): Lens = l

fun p1(x: List<String>, y: String): Lens =
    h(
        y,
        Lens(1) { x },
        y
    )

fun p2(x: List<String>, y: String): Lens {
    val r = h(
        y,
        Lens(1) { x },
        y
    )
    return r
}

fun p3(x: List<String>, y: String): Lens {
    return h(
        y,
        Lens(1) { x }, y)
}

fun p4(x: List<String>, y: String): Lens = h(y,
        Lens(1) { x }, y)
fun k(l: Lens): Lens = l
fun p5(x: List<String>, y: String): Lens =
    h(
        y,
        k(
            Lens(1) { x }
        ),
        y
    )

fun p6(x: List<String>): Lens {
    val r = Lens(
        1
    ) { x }
    return r
}

fun p7(x: List<String>): Lens {
    val r =
        Lens(1) { x }
    return r
}

fun p8(x: List<String>, y: String): Lens {
    println(y)
    k(
        Lens(1) { x })
    return k(Lens(2,
        { x }))
}
fun q1(x: String): String = listOf(x)
    .joinToString(
        "") { x + it }

fun q2(x: String): String = listOf(x).joinToString(
        "",
        transform = { x + it })

fun q3(x: String): String =
    listOf(x)
        .map { it }
        .joinToString(
        "",
        transform = { x + it })

