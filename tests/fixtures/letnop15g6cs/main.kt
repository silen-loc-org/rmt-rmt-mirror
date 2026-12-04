package p

fun q4(x: String): String =
    listOf(x).let { listOf(x).joinToString(
        "",
        transform = { x + it }) }
