package p

fun a(xs: Array<String>, sb: StringBuilder) { xs.forEach { sb.append(it) } }
fun b(xs: Array<String>) { xs.forEach { println(it) } }
fun c(xs: List<String>, sb: StringBuilder) { xs.forEach { sb.append(it) } }
fun d(xs: Array<String>, sb: StringBuilder) {
    xs.forEach {
        sb.append(it)
    }
}
fun e(xs: List<String>, sb: StringBuilder) = sb.apply { xs.forEach { append(it) } }
