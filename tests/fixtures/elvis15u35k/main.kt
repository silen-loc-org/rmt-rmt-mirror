// An elvis on a platform Integer from a Java call.
fun pick(p: String): Int {
    val maybe = Integer.getInteger(p) ?: Integer.valueOf(11)
    return maybe + 1
}

fun main() {
    println(pick("rmt.sweep.absent.zz"))
}
