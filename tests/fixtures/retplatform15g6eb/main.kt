package p

fun a(sb: StringBuilder): String = sb.toString()
fun b(sb: StringBuilder): String = sb.append("x").toString()
fun c(sb: StringBuilder): String { return sb.toString() }
fun d(sb: StringBuilder) = sb.toString()
fun e(s: String): String = System.getProperty(s)
fun f(x: java.util.Date): String = x.toString()
