enum class Variation { Bold, Italic, Underline }

enum class Size { Small, Large }

fun pseudo(v: Variation): String = when (v) {
    Variation.Bold -> "*"
    Variation.Italic -> "_"
    else -> "-"
}

fun label(s: Size): Int {
    when (s) {
        Size.Large -> println("large")
        Size.Small -> println("small")
    }
    return 1
}

fun both(v: Variation): String {
    val x = v
    return when (x) {
        Variation.Underline -> "u"
        Variation.Bold -> "b"
        Variation.Italic -> "i"
    }
}

fun main() {
    println(pseudo(Variation.Bold))
    println(label(Size.Small))
    println(both(Variation.Italic))
}
