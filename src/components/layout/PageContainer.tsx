import { motion, AnimatePresence } from "framer-motion";
import { ReactNode } from "react";

type PageContainerProps = {
  currentPage: string;
  children: ReactNode;
};

export function PageContainer({ currentPage, children }: PageContainerProps) {
  return (
    <main className="flex-1 overflow-hidden">
      <AnimatePresence mode="wait">
        <motion.div
          key={currentPage}
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -8 }}
          transition={{ duration: 0.15, ease: "easeOut" }}
          className="h-full overflow-y-auto p-6"
        >
          {children}
        </motion.div>
      </AnimatePresence>
    </main>
  );
}
