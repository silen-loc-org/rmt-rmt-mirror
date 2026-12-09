fun box(w: Int = 3, h: Int = 2, label: String = "box") = "$label ${w * h}"
fun main() { println(box()); println(box(h = 5)); println(box(label = "x", w = 1)) }
