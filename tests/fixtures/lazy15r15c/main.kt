class Status(val code: Int) {
    companion object {
        val label by lazy { "status" }
    }
}

fun main() {
    println(Status.label)
}
