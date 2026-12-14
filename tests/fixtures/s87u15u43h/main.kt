fun main() { val r = try { "12".toInt() } catch (e: NumberFormatException) { 0 }; println(r); val q = try { "z".toInt() } catch (e: NumberFormatException) { -1 }; println(q) }
