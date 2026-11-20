class Status(val code: Int) {
    val large by lazy { code > 3 }
}

fun main() {
    println(Status(5).large)
}
