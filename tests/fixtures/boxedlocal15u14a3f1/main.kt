fun unusedAny() {
    val x: Any = 7
    println(1)
}

fun unusedNullable() {
    val x: Int? = 7
    println(2)
}

fun isOnly() {
    val box: Any = 7
    println(box is Int)
}

fun isTwice() {
    val box: Any = 7
    println(box is Int)
    println(box is Int)
}

fun isOther() {
    val box: Any = 7
    println(box is String)
}

fun readBack() {
    val x: Any = 7
    println(x is Int)
    println(x)
}

fun longIs() {
    val box: Any = 7L
    println(box is Long)
}

fun main() {
    unusedAny()
    unusedNullable()
    isOnly()
    isTwice()
    isOther()
    readBack()
    longIs()
}
