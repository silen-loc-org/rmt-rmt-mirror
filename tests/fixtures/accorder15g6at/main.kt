import java.time.format.DateTimeFormatter

class Holder(val s: String) {
    fun render(): Int = FMT.hashCode() + s.strip().length

    companion object {
        fun count() = formats.size
    }
}

private fun String.strip() = trim()
private val FMT = DateTimeFormatter.ofPattern("yyyy")
private val formats = listOf(FMT)

fun main() {
    println(Holder(" a ").render() > 0)
    println(Holder.count())
}
